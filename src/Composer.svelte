<script module lang="ts">
  // Unsent text per channel, so it survives a look at another channel.
  const drafts = new Map<string, string>();
</script>

<script lang="ts">
  import { onDestroy, tick, untrack } from "svelte";
  import { channelName, discord, displayName, editMessage, sendMessage, tokens, type Message } from "./discord.svelte";
  import { complete, encode, type Token } from "./tokens";

  let { replyTo = $bindable(), editing = $bindable() }: { replyTo?: Message; editing?: Message } = $props();

  // The limit without Nitro. Discord decides, because AstroCord does not know who has Nitro.
  const LIMIT = 2000;
  const MAX_FILES = 10;

  const channelId = discord.channel?.id ?? "";
  let text = $state(drafts.get(channelId) ?? "");
  // What was being written before an edit started.
  let draft = "";
  let files = $state<File[]>([]);
  let sending = $state(false);
  let error = $state("");
  let input = $state<HTMLTextAreaElement>();
  let picker = $state<HTMLInputElement>();
  let suggestions = $state<Token[]>([]);
  let selected = $state(0);

  const rows = $derived(Math.min(8, text.split("\n").length));

  $effect(() => {
    const message = editing;
    untrack(() => {
      error = "";
      suggestions = [];
      if (message) {
        draft = text;
        text = message.content;
      }
    });
    if (message) input?.focus();
    return () => {
      if (message) text = draft;
    };
  });
  onDestroy(() => drafts.set(channelId, editing ? draft : text));
  $effect(() => {
    if (replyTo) input?.focus();
  });

  function cancel() {
    replyTo = undefined;
    editing = undefined;
  }

  async function submit() {
    const written = text;
    const target = editing;
    const reply = replyTo;
    if (sending || (!written.trim() && !(files.length && !target))) return;
    sending = true;
    error = "";
    try {
      if (target) {
        await editMessage(target, written.trim());
        if (editing === target) editing = undefined;
      } else {
        const sent = files;
        await sendMessage(channelId, { content: encode(written.trim(), tokens()), replyTo: reply?.id, files: sent });
        // Keep what was typed or added while the message was on its way.
        if (editing) draft = "";
        else text = text.startsWith(written) ? text.slice(written.length) : text;
        files = files.filter((file) => !sent.includes(file));
        if (replyTo === reply) replyTo = undefined;
        if (drafts.get(channelId) === written) drafts.delete(channelId);
      }
    } catch (reason) {
      error = String(reason);
    } finally {
      sending = false;
    }
  }

  function suggest() {
    selected = 0;
    suggestions = input && !editing ? complete(text.slice(0, input.selectionStart), tokens()) : [];
  }

  async function insert(token: Token) {
    if (!input) return;
    const caret = input.selectionStart;
    const start = text.slice(0, caret).search(/[@#:][^\s@#:]*$/);
    text = `${text.slice(0, start)}${token.text} ${text.slice(caret)}`;
    suggestions = [];
    await tick();
    input.focus();
    input.setSelectionRange(start + token.text.length + 1, start + token.text.length + 1);
  }

  function onkeydown(event: KeyboardEvent) {
    // Enter can also confirm a character that is being composed.
    if (event.isComposing) return;
    if (suggestions.length) {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (step) selected = (selected + step + suggestions.length) % suggestions.length;
      else if (event.key === "Enter" || event.key === "Tab") insert(suggestions[selected]);
      else if (event.key === "Escape") suggestions = [];
      else return;
      event.preventDefault();
    } else if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      submit();
    } else if (event.key === "Escape") cancel();
  }

  function add() {
    if (!picker) return;
    const all = [...files, ...(picker.files ?? [])];
    files = all.slice(0, MAX_FILES);
    error = all.length > MAX_FILES ? `Discord takes at most ${MAX_FILES} files per message.` : "";
    picker.value = "";
    input?.focus();
  }
</script>

<form
  onsubmit={(event) => {
    event.preventDefault();
    submit();
  }}
>
  {#if suggestions.length}
    <ul id="suggestions" role="listbox" aria-label="Suggestions">
      {#each suggestions as token, index (token.code)}
        <!-- svelte-ignore a11y_click_events_have_key_events (the text field handles the keys) -->
        <li
          id="suggestion-{index}"
          role="option"
          aria-selected={index === selected}
          onpointerdown={(event) => event.preventDefault()}
          onclick={() => insert(token)}
        >
          {token.text} <span>{token.label}</span>
        </li>
      {/each}
    </ul>
  {/if}
  {#if editing || replyTo}
    <div class="context">
      <span>{editing ? "Editing your message" : replyTo && `Replying to ${displayName(replyTo.author)}`}</span>
      <button type="button" onclick={cancel}>Cancel</button>
    </div>
  {/if}
  {#if files.length && !editing}
    <ul class="files" aria-label="Files to send">
      {#each files as file}
        <li>
          <span>{file.name}</span>
          <button type="button" aria-label="Remove {file.name}" onclick={() => (files = files.filter((f) => f !== file))}>
            Remove
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="field">
    {#if !editing}
      <input type="file" multiple hidden bind:this={picker} onchange={add} />
      <button type="button" onclick={() => picker?.click()}>Attach</button>
    {/if}
    <textarea
      {rows}
      aria-label="Message {discord.channel && channelName(discord.channel)}"
      placeholder="Write a message"
      role="combobox"
      aria-autocomplete="list"
      aria-expanded={suggestions.length > 0}
      aria-controls="suggestions"
      aria-activedescendant={suggestions.length ? `suggestion-${selected}` : undefined}
      bind:this={input}
      bind:value={text}
      oninput={suggest}
      onblur={() => (suggestions = [])}
      {onkeydown}
    ></textarea>
    <button class="send" aria-disabled={sending}>{editing ? "Save" : sending ? "Sending" : "Send"}</button>
  </div>
  {#if text.length > LIMIT}
    <p>{text.length} characters. The limit is {LIMIT} without Nitro.</p>
  {/if}
  <p class="error" role="alert">{error}</p>
</form>

<style>
  form {
    position: relative;
    flex: none;
    padding: 0 24px 24px;
  }

  .field {
    display: flex;
    gap: 4px;
    align-items: flex-end;
    padding: 4px;
    border: 1px solid var(--control-line);
    border-radius: 12px;
    background: var(--well);
  }

  .field:focus-within {
    border-color: var(--star);
  }

  textarea {
    flex: 1;
    min-width: 0;
    padding: 6px 8px;
    border: 0;
    outline: none;
    background: none;
    color: var(--text);
    font: inherit;
    line-height: 24px;
    resize: none;
  }

  textarea::placeholder {
    color: var(--muted);
  }

  button {
    flex: none;
    height: 36px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--muted);
    cursor: pointer;
  }

  button:hover {
    background: var(--raised);
    color: var(--text);
  }

  .send {
    background: var(--text);
    color: var(--well);
    font-weight: 500;
  }

  .send:hover {
    background: var(--star);
    color: var(--well);
  }

  .context,
  .files li {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
    color: var(--muted);
    font-size: 14px;
  }

  .context button,
  .files button {
    height: 28px;
    padding: 0 8px;
    font-size: 14px;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 4px 0 8px;
  }

  .files li {
    max-width: 100%;
    padding: 4px 4px 4px 12px;
    border-radius: 8px;
    background: var(--raised);
    color: var(--text);
  }

  .files span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  #suggestions {
    position: absolute;
    z-index: 1;
    bottom: calc(100% + 4px);
    left: 24px;
    width: min(360px, calc(100% - 48px));
    padding: 4px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--raised);
  }

  #suggestions li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 4px 8px;
    border-radius: 8px;
    cursor: pointer;
    overflow-wrap: anywhere;
  }

  #suggestions [aria-selected="true"],
  #suggestions li:hover {
    background: var(--ground);
  }

  #suggestions span {
    color: var(--muted);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: 14px;
  }

  p:not(:empty) {
    margin-top: 8px;
  }

  .error {
    color: var(--error);
  }
</style>
