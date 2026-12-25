<script lang="ts">
  import {
    ALL_MESSAGES,
    changeSettings,
    INHERIT,
    notifications,
    NOTHING,
    ONLY_MENTIONS,
    type Channel,
  } from "./discord.svelte";

  let { channel }: { channel: Channel } = $props();

  const LEVELS = [
    { value: ALL_MESSAGES, label: "All messages" },
    { value: ONLY_MENTIONS, label: "Only mentions" },
    { value: NOTHING, label: "Nothing" },
  ];

  const current = $derived(notifications(channel));
  let saving = $state(false);
  let error = $state("");
  let top = $state(0);

  async function change(scope: "server" | "channel", value: Parameters<typeof changeSettings>[2]) {
    if (saving) return;
    saving = true;
    error = "";
    try {
      await changeSettings(channel, scope, value);
    } catch (reason) {
      error = String(reason);
    } finally {
      saving = false;
    }
  }
</script>

{#snippet settings(scope: "server" | "channel", title: string, muted: boolean, level: number)}
  <fieldset aria-busy={saving}>
    <legend>{title}</legend>
    <label>
      <!-- The controls keep showing the current setting until Discord accepts the change. -->
      <input
        type="checkbox"
        checked={muted}
        onchange={({ currentTarget }) => {
          const value = currentTarget.checked;
          currentTarget.checked = muted;
          change(scope, { muted: value });
        }}
      />
      Mute
    </label>
    {#if channel.guild_id}
      <label>
        Notify about
        <select
          value={level}
          onchange={({ currentTarget }) => {
            const value = Number(currentTarget.value);
            currentTarget.value = String(level);
            change(scope, { level: value });
          }}
        >
          {#if scope === "channel"}<option value={INHERIT}>Same as server</option>{/if}
          {#each LEVELS as { value, label } (value)}<option {value}>{label}</option>{/each}
        </select>
      </label>
    {/if}
  </fieldset>
{/snippet}

<button popovertarget="notifications" onclick={({ currentTarget }) => (top = currentTarget.getBoundingClientRect().bottom + 12)}>Notifications</button>
<div id="notifications" popover="auto" style:top="{top}px">
  {@render settings("channel", channel.guild_id ? "This channel" : "This conversation", current.ownMuted, current.ownLevel)}
  {#if channel.guild_id}
    {@render settings("server", "Whole server", current.serverMuted, current.serverLevel)}
  {/if}
  <p role="alert">{error}</p>
</div>

<style>
  button {
    flex: none;
    height: 32px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--muted);
    font-size: 14px;
    cursor: pointer;
  }

  button:hover {
    background: var(--raised);
    color: var(--text);
  }

  [popover] {
    inset: auto 24px auto auto;
    width: 320px;
    margin: 0;
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--raised);
    color: var(--text);
  }

  fieldset {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    border: 0;
  }

  fieldset + fieldset {
    margin-top: 20px;
  }

  legend {
    margin-bottom: 4px;
    padding: 0;
    font-weight: 500;
  }

  label {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: 32px;
  }

  select {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--control-line);
    border-radius: 8px;
    background: var(--well);
    color: inherit;
    font: inherit;
  }

  p {
    margin: 0;
    color: var(--error);
    font-size: 14px;
  }

  p:not(:empty) {
    margin-top: 12px;
  }
</style>
