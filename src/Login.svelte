<script lang="ts">
  import Constellation from "./Constellation.svelte";
  import { connect, discord } from "./discord.svelte";

  let token = $state("");
  let user = $state(false);
  let stealth = $state(false);
  let connecting = $state(false);
  let input = $state<HTMLInputElement>();

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (connecting) return;
    discord.loginError = "";
    if (!token.trim()) {
      discord.loginError = "Paste a token first.";
      input?.focus();
      return;
    }
    connecting = true;
    try {
      await connect({ token, user, stealth });
    } catch (reason) {
      discord.loginError = String(reason);
      input?.focus();
    } finally {
      connecting = false;
    }
  }
</script>

<main>
  <div>
    <h1>Sign in to AstroCord</h1>
    <form onsubmit={submit} novalidate>
      <fieldset>
        <legend>Account</legend>
        <label><input type="radio" bind:group={user} value={false} /> Bot</label>
        <label><input type="radio" bind:group={user} value={true} /> Your own account</label>
      </fieldset>
      {#if user}
        <p class="warning">
          Discord does not allow other clients for your own account and can ban you for using one. Try an account you can
          afford to lose.
        </p>
        <label class="option">
          <input type="checkbox" bind:checked={stealth} aria-describedby="stealth-note" />
          Stealth mode
        </label>
        <p id="stealth-note" class="note">
          Sends the user agent and client details of Discord in Chrome. Discord may still notice.
        </p>
      {/if}
      <label class="field" for="token">{user ? "Account token" : "Bot token"}</label>
      <input
        id="token"
        type="password"
        autocomplete="off"
        spellcheck="false"
        bind:this={input}
        bind:value={token}
        aria-invalid={discord.loginError !== ""}
        aria-describedby="token-error token-note"
      />
      <p id="token-error" class="error" role="alert">{discord.loginError}</p>
      <p id="token-note" class="note">
        {user
          ? "Anyone with this token controls your account."
          : "Copy it from the Bot page in the Discord Developer Portal."}
        AstroCord sends it only to Discord and saves it in your system keychain.
      </p>
      <button aria-disabled={connecting}>{connecting ? "Connecting" : "Connect"}</button>
    </form>
  </div>
  <div class="sky"><Constellation joined={false} /></div>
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

  fieldset {
    display: flex;
    gap: 24px;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend,
  .field {
    display: block;
    margin-bottom: 8px;
    padding: 0;
    font-weight: 500;
  }

  .field {
    margin-top: 24px;
  }

  fieldset label,
  .option {
    display: flex;
    gap: 8px;
    align-items: center;
    min-height: 32px;
  }

  .warning {
    margin-top: 12px;
    color: var(--star);
  }

  .option {
    margin-top: 12px;
  }

  .option + .note {
    margin-top: 0;
  }

  #token {
    width: 100%;
    height: 44px;
    padding: 0 12px;
    border: 1px solid var(--control-line);
    border-radius: 8px;
    background: var(--well);
    color: var(--text);
  }

  #token[aria-invalid="true"] {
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
