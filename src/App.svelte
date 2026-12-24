<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import Constellation from "./Constellation.svelte";

  type User = { id: string; username: string; global_name: string | null };

  let token = $state("");
  let bot = $state<User>();
  let error = $state("");
  let checking = $state(false);
  let input = $state<HTMLInputElement>();

  async function check(event: SubmitEvent) {
    event.preventDefault();
    if (checking) return;
    error = "";
    if (!token.trim()) {
      error = "Paste a bot token first.";
      input?.focus();
      return;
    }
    checking = true;
    try {
      bot = await invoke<User>("check_bot_token", { token });
      token = "";
    } catch (reason) {
      error = String(reason);
      input?.focus();
    } finally {
      checking = false;
    }
  }
</script>

<main>
  <div class="panel">
    {#if bot}
      <div role="status">
        <h1>{bot.global_name ?? bot.username}</h1>
        <p>This token works. It belongs to the bot {bot.username}.</p>
      </div>
      <button type="button" onclick={() => (bot = undefined)}>Check another token</button>
    {:else}
      <h1>Add your bot to AstroCord</h1>
      <p>Copy its token from the Bot page in the Discord Developer Portal.</p>
      <form onsubmit={check} novalidate>
        <label for="token">Bot token</label>
        <input
          id="token"
          type="password"
          autocomplete="off"
          spellcheck="false"
          bind:this={input}
          bind:value={token}
          aria-invalid={error !== ""}
          aria-describedby="token-error token-note"
        />
        <p id="token-error" class="error" role="alert">{error}</p>
        <p id="token-note" class="note">AstroCord sends the token only to Discord and does not save it.</p>
        <button aria-disabled={checking}>{checking ? "Checking token" : "Check token"}</button>
      </form>
    {/if}
  </div>
  <div class="sky"><Constellation joined={bot !== undefined} /></div>
</main>

<style>
  main {
    display: grid;
    grid-template-columns: minmax(0, 400px) minmax(0, 440px);
    align-items: center;
    justify-content: space-evenly;
    gap: 48px;
    min-height: 100vh;
    padding: 48px;
  }

  h1 {
    margin: 0 0 8px;
    font-size: 32px;
    font-weight: 500;
    line-height: 40px;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
    text-wrap: balance;
  }

  p {
    margin: 0;
    color: var(--muted);
    text-wrap: balance;
  }

  form {
    margin-top: 32px;
  }

  label {
    display: block;
    margin-bottom: 8px;
    font-weight: 500;
  }

  input {
    width: 100%;
    height: 44px;
    padding: 0 12px;
    border: 1px solid var(--control-line);
    border-radius: 8px;
    background: var(--well);
    color: var(--text);
  }

  input[aria-invalid="true"] {
    border-color: var(--error);
  }

  .error:not(:empty) {
    margin-top: 8px;
    color: var(--error);
  }

  .note {
    margin-top: 8px;
    font-size: 14px;
  }

  button {
    height: 44px;
    margin-top: 24px;
    padding: 0 20px;
    border: 0;
    border-radius: 8px;
    background: var(--text);
    color: var(--well);
    font-weight: 500;
    cursor: pointer;
    transition: background-color 120ms var(--ease);
  }

  button:hover {
    background: #fff;
  }

  button[aria-disabled="true"] {
    background: var(--muted);
    cursor: default;
  }

  @media (max-width: 799px) {
    main {
      grid-template-columns: minmax(0, 400px);
      align-content: center;
      justify-content: center;
      gap: 32px;
    }

    .sky {
      order: -1;
      width: 120px;
    }
  }
</style>
