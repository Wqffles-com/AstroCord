<script lang="ts">
  import { channelName, discord, displayName, guildOf, isReadable, open, openLink, people, type User } from "./discord.svelte";
  import { parse, type Node } from "./markdown";
  import Spoiler from "./Spoiler.svelte";

  let { text, mentions = [] }: { text: string; mentions?: User[] } = $props();

  const guild = $derived(guildOf(discord.channel));
  const nodes = $derived(parse(text));

  function userName(id: string) {
    const user = mentions.find((user) => user.id === id) ?? people().find((user) => user.id === id);
    return user ? displayName(user) : "unknown user";
  }

  const STYLES: Record<string, Intl.DateTimeFormatOptions> = {
    t: { timeStyle: "short" },
    T: { timeStyle: "medium" },
    d: { dateStyle: "short" },
    D: { dateStyle: "long" },
    f: { dateStyle: "long", timeStyle: "short" },
    F: { dateStyle: "full", timeStyle: "short" },
  };
  const UNITS = [
    ["year", 31_536_000],
    ["month", 2_592_000],
    ["day", 86_400],
    ["hour", 3600],
    ["minute", 60],
    ["second", 1],
  ] as const;

  function when(at: number, style: string) {
    if (Number.isNaN(new Date(at).getTime())) return "unknown time";
    if (style !== "R") return new Intl.DateTimeFormat(undefined, STYLES[style]).format(at);
    const seconds = Math.round((at - Date.now()) / 1000);
    const [unit, size] = UNITS.find(([, size]) => Math.abs(seconds) >= size) ?? UNITS[5];
    return new Intl.RelativeTimeFormat(undefined, { numeric: "auto" }).format(Math.round(seconds / size), unit);
  }
</script>

{#snippet render(nodes: Node[])}
  {#each nodes as node}
    {#if node.type === "text"}{node.text}
    {:else if node.type === "bold"}<strong>{@render render(node.children)}</strong>
    {:else if node.type === "italic"}<em>{@render render(node.children)}</em>
    {:else if node.type === "underline"}<u>{@render render(node.children)}</u>
    {:else if node.type === "strike"}<s>{@render render(node.children)}</s>
    {:else if node.type === "spoiler"}<Spoiler>{@render render(node.children)}</Spoiler>
    {:else if node.type === "code"}<code>{node.text}</code>
    {:else if node.type === "block"}<pre><code>{node.text}</code></pre>
    {:else if node.type === "quote"}<blockquote>{@render render(node.children)}</blockquote>
    {:else if node.type === "small"}<div class="small">{@render render(node.children)}</div>
    {:else if node.type === "heading"}<div class="heading h{node.level}">{@render render(node.children)}</div>
    {:else if node.type === "list"}<ul>{#each node.items as item}<li>{@render render(item)}</li>{/each}</ul>
    {:else if node.type === "link"}<a
        href={node.url}
        title={node.url}
        onclick={(event) => (event.preventDefault(), openLink(node.url))}>{@render render(node.children)}</a>
    {:else if node.type === "user"}<span class="mention">@{userName(node.id)}</span>
    {:else if node.type === "role"}<span class="mention"
        >@{guild?.roles.find(({ id }) => id === node.id)?.name ?? "unknown role"}</span>
    {:else if node.type === "channel"}
      {const channel = $derived(discord.channels.find(({ id }) => id === node.id))}
      {#if channel && isReadable(channel)}<button class="mention" onclick={() => open(channel)}
          >#{channelName(channel)}</button>
      {:else}<span class="mention">#{channel ? channelName(channel) : "unknown channel"}</span>{/if}
    {:else if node.type === "everyone"}<span class="mention">{node.text}</span>
    {:else if node.type === "emoji"}<img
        src="https://cdn.discordapp.com/emojis/{node.id}.{node.animated ? 'gif' : 'webp'}?size=48"
        alt=":{node.name}:"
        title=":{node.name}:" />
    {:else if node.type === "time"}<time title={when(node.at, "F")}>{when(node.at, node.style)}</time>
    {/if}
  {/each}
{/snippet}

<div class="markdown">{@render render(nodes)}</div>

<style>
  .markdown {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  strong {
    font-weight: 600;
  }

  a {
    color: var(--star);
    text-decoration-color: transparent;
    text-underline-offset: 2px;
    transition: text-decoration-color 120ms var(--ease);
  }

  a:hover {
    text-decoration-color: currentColor;
  }

  code {
    padding: 0 4px;
    border-radius: 4px;
    background: var(--well);
    font: 14px/20px ui-monospace, "Cascadia Mono", Menlo, monospace;
  }

  pre {
    margin: 4px 0;
    padding: 12px;
    border-radius: 8px;
    background: var(--well);
    white-space: pre-wrap;
  }

  pre code {
    padding: 0;
    background: none;
  }

  blockquote {
    margin: 4px 0;
    padding-left: 12px;
    border-left: 2px solid var(--control-line);
  }

  .heading {
    margin: 8px 0 4px;
    font-weight: 500;
  }

  .h1 {
    font-size: 24px;
    line-height: 32px;
  }

  .h2 {
    font-size: 20px;
    line-height: 28px;
  }

  .h3 {
    font-size: 18px;
    line-height: 24px;
  }

  .small {
    color: var(--muted);
    font-size: 14px;
  }

  ul {
    margin: 4px 0;
    padding-left: 20px;
    list-style: disc;
  }

  .mention {
    padding: 0 4px;
    border: 0;
    border-radius: 4px;
    background: rgb(242 212 121 / 0.12);
    color: var(--star);
    font: inherit;
    font-weight: 500;
  }

  button.mention {
    cursor: pointer;
  }

  button.mention:hover {
    background: rgb(242 212 121 / 0.24);
  }

  img {
    width: 24px;
    height: 24px;
    object-fit: contain;
    vertical-align: -6px;
  }
</style>
